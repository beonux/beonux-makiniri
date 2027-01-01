// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Windows put away: the yellow button of a title bar. Written from what
//! the button has to do, for the Beonux window manager (plan D35).
//!
//! **Data.** A window put away is in no strip. The layout keeps it with
//! the column it had, or its floating place, and with the dialogs that
//! belong to it, in the order the windows were put away. This is not a window set aside (`layout_aside`):
//! that one returns to the workspace it left, this one to the workspace
//! in use, because the person asks for it there.

use super::Layout;
use crate::strip::{Group, Loose};
use crate::{Rect, WindowId};

/// A window put away, what leaves with it, and the area it was in.
#[derive(Clone, Debug)]
pub(crate) struct Away {
    window: WindowId,
    group: Group,
    area: Rect,
}

impl Layout {
    /// Put `window` away with its dialogs, or a dialog with its window:
    /// they leave their workspace, and
    /// the focus goes where it would if the window had closed. One already away, set
    /// aside or unknown changes nothing.
    pub fn put_away(&mut self, window: WindowId) {
        if let Some(strip) = self.strip_of(window) {
            let window = strip.owner(window);
            let (area, group) = (strip.viewport(), strip.take_group(window));
            self.away.push(Away { window, group, area });
            self.tidy();
        }
    }

    /// Bring a window that was put away back to the workspace in use,
    /// right of the focus and as wide as it was, with its dialogs, and
    /// focus it. One of its dialogs brings it back too. A window not away
    /// changes nothing.
    pub fn bring_back(&mut self, window: WindowId) {
        let holds = |a: &Away| a.group.ids().any(|w| w == window);
        if let Some(at) = self.away.iter().position(holds) {
            let Away { group, area, .. } = self.away.remove(at);
            self.current_mut().put_group(group, area);
            self.tidy();
        }
    }

    /// The windows put away, the first one first.
    pub fn away(&self) -> impl Iterator<Item = WindowId> + '_ {
        self.away.iter().map(|a| a.window)
    }

    /// Open `window` floating, `size` wide and high: a dialog over the
    /// middle of `parent`, on that window's workspace; any other on
    /// display `display`'s shown workspace. The dialog of a window that is
    /// away stays away with it. A window the layout holds stays where it
    /// is.
    ///
    /// # Errors
    ///
    /// When the window has no parent here and there is no such display.
    pub fn float(
        &mut self,
        window: WindowId,
        parent: Option<WindowId>,
        size: (f64, f64),
        display: usize,
    ) -> Result<(), String> {
        if self.knows(window) || self.floats_away(window, parent, size) {
            return Ok(());
        }
        self.float_on_workspace(window, parent, size, display)?;
        self.tidy();
        Ok(())
    }

    fn float_on_workspace(
        &mut self,
        window: WindowId,
        parent: Option<WindowId>,
        size: (f64, f64),
        display: usize,
    ) -> Result<(), String> {
        if !self.floats_with(window, parent, size) {
            let display = self.row_or(display)?;
            self.displays[display].shown_mut().float_new(window, None, size);
        }
        Ok(())
    }

    /// Put a dialog with its `parent` that is on a workspace, if that is so.
    fn floats_with(&mut self, window: WindowId, parent: Option<WindowId>, size: (f64, f64)) -> bool {
        let strip = parent.and_then(|p| self.strip_of(p));
        strip.map(|s| s.float_new(window, parent, size)).is_some()
    }

    /// Put a dialog with its `parent` that is away, if that is so.
    fn floats_away(&mut self, window: WindowId, parent: Option<WindowId>, size: (f64, f64)) -> bool {
        let hidden = |a: &&mut Away| a.group.ids().any(|w| Some(w) == parent);
        let found = self.away.iter_mut().find(hidden);
        found
            .map(|a| a.group.loose.push(Loose::new(window, parent, size, a.area, a.area)))
            .is_some()
    }

    fn knows(&self, window: WindowId) -> bool {
        let all = self.ids().chain(self.aside_ids()).chain(self.away_ids());
        all.into_iter().any(|w| w == window)
    }

    /// Every window that is away, the dialogs too.
    pub fn away_ids(&self) -> impl Iterator<Item = WindowId> + '_ {
        self.away.iter().flat_map(|a| a.group.ids())
    }

    /// Forget `window` if it is away, as when its program ends. Dialogs
    /// left without their window stay away under the first one's name.
    pub(crate) fn drop_away(&mut self, window: WindowId) {
        self.away.retain_mut(|a| {
            a.group.forget(window);
            let first = a.group.ids().next();
            if a.window == window {
                a.window = first.unwrap_or(window);
            }
            first.is_some()
        });
    }
}

#[cfg(test)]
#[path = "layout_away_tests.rs"]
mod tests;
