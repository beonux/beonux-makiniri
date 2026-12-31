// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The workspaces as a bar shows them, and going to one of them (plan
//! D35).

use super::Layout;
use crate::{Rect, WindowId};

/// One workspace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Space<'a> {
    /// Its number for good.
    pub number: u64,
    /// Its display's key.
    pub key: u64,
    /// Its place on its display, from 0.
    pub place: usize,
    /// Its name, if it has one.
    pub name: Option<&'a str>,
    /// Whether its display shows it.
    pub shown: bool,
    /// Whether it has the focus; exactly one has.
    pub focused: bool,
    /// The window that has the focus when it does.
    pub window: Option<WindowId>,
}

impl Layout {
    /// Whether `window` stays at a side while its columns scroll.
    #[must_use]
    pub fn is_pinned(&self, window: WindowId) -> bool {
        self.strips().any(|s| s.is_pinned(window))
    }

    /// Every workspace, display by display, top to bottom.
    pub fn spaces(&self) -> impl Iterator<Item = Space<'_>> + '_ {
        self.displays.iter().enumerate().flat_map(move |(d, display)| {
            let strips = display.workspaces.iter().enumerate();
            strips.map(move |(place, strip)| Space {
                number: strip.number(),
                key: display.key,
                place,
                name: self.names.get(place).filter(|_| d == 0).map(String::as_str),
                shown: place == display.active,
                focused: place == display.active && d == self.focus,
                window: strip.focused(),
            })
        })
    }

    /// Call `each` with every window of every workspace: its display and
    /// its workspace, both from 0, and the frame it has when that
    /// workspace is shown. An overview draws them all.
    pub fn each_everywhere(&self, mut each: impl FnMut(usize, usize, WindowId, Rect)) {
        for (at, display) in self.displays.iter().enumerate() {
            for (place, strip) in display.workspaces.iter().enumerate() {
                strip.each_frame(|window, rect| each(self.screen(at, strip, rect), place, window, rect));
            }
        }
    }

    /// Show the workspace with this number on its display, and focus it.
    ///
    /// # Errors
    ///
    /// When it is no longer there; nothing changes then.
    pub fn go_to(&mut self, number: u64) -> Result<(), String> {
        let place = |d: &super::Display| d.workspaces.iter().position(|s| s.number() == number);
        let mut found = self.displays.iter().enumerate();
        let (display, at) = found
            .find_map(|(d, display)| place(display).map(|at| (d, at)))
            .ok_or("no such workspace")?;
        self.focus = display;
        self.displays[display].show(at);
        self.tidy();
        Ok(())
    }

    /// Focus the display with this key.
    ///
    /// # Errors
    ///
    /// When there is none; nothing changes then.
    pub fn go_to_display(&mut self, key: u64) -> Result<(), String> {
        let at = self.displays.iter().position(|d| d.key == key);
        self.focus_at(at.ok_or("no such display")?);
        Ok(())
    }
}

#[cfg(test)]
#[path = "layout_spaces_tests.rs"]
mod tests;
