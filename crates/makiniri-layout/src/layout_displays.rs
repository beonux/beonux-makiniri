// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! A display change as one step (plan P1.16, F19). The platform sends the
//! whole new arrangement at once, each display named by its key, and the
//! layout moves to it in one change, so nothing is ever planned for half
//! an arrangement. A display kept keeps its workspaces, which fill its new
//! area. The workspaces of a display gone move to the first display, each
//! remembering its home, and go back when a display with that key
//! returns. The focused window stays focused, and a window set aside
//! keeps its display by key.

use super::{Display, Layout, MAX_DISPLAYS};
use crate::{Rect, Strip};

impl Layout {
    /// Take `displays`, left to right, each a key and an empty strip
    /// filling its area, in place of the displays there are.
    ///
    /// # Errors
    ///
    /// No display, more than [`MAX_DISPLAYS`], or a key named twice; the
    /// layout is then unchanged.
    pub fn rearrange(&mut self, displays: Vec<(u64, Strip)>) -> Result<(), String> {
        check(&displays)?;
        let focused = self.focused();
        self.leave_row();
        let old: Vec<u64> = self.displays.iter().map(|d| d.key).collect();
        let focus_key = old[self.focus];
        let gone = self.rebuild_displays(displays);
        let keys: Vec<u64> = self.displays.iter().map(|d| d.key).collect();
        self.rehome(gone, &keys);
        self.remap_aside(&old);
        self.focus = keys.iter().position(|k| *k == focus_key).unwrap_or(0);
        self.tidy();
        if let Some(window) = focused {
            self.focus(window);
        }
        Ok(())
    }

    fn rebuild_displays(&mut self, displays: Vec<(u64, Strip)>) -> Vec<Display> {
        let mut gone = std::mem::take(&mut self.displays);
        for (key, strip) in displays {
            let kept = gone.iter().position(|d| d.key == key).map(|at| gone.remove(at));
            let mut display = kept.unwrap_or_else(|| Display::new(strip.clone(), key));
            for workspace in &mut display.workspaces {
                workspace.reframe(strip.viewport(), strip.gap());
            }
            self.displays.push(display);
        }
        gone
    }

    /// The workspaces of the displays that are `gone` go to the first one,
    /// and those whose own display is back return to it.
    fn rehome(&mut self, gone: Vec<Display>, keys: &[u64]) {
        let mut moving: Vec<Strip> = gone.into_iter().flat_map(Display::leave).collect();
        for display in &mut self.displays {
            let own = display.key;
            moving.extend(display.release(|home| home != own && keys.contains(&home)));
        }
        for strip in moving {
            let to = strip.home().and_then(|h| keys.iter().position(|k| *k == h));
            self.displays[to.unwrap_or(0)].receive(strip);
        }
    }

    /// The free space of the display `key` changed, as when a bar comes,
    /// goes or grows: its workspaces fill the new area, and its windows
    /// stay where they are among each other.
    ///
    /// # Errors
    ///
    /// No display with that key, or an area no strip can fill; the layout
    /// is then unchanged.
    pub fn set_area(&mut self, key: u64, area: Rect, gap: f64) -> Result<(), String> {
        Strip::checked(area, gap)?;
        if self.row {
            return Err("the displays of one row change together".into());
        }
        let display = self
            .displays
            .iter_mut()
            .find(|d| d.key == key)
            .ok_or("no such display")?;
        display.workspaces.iter_mut().for_each(|w| w.reframe(area, gap));
        Ok(())
    }

    /// The displays' keys, left to right.
    pub fn keys(&self) -> impl Iterator<Item = u64> + '_ {
        self.displays.iter().map(|d| d.key)
    }
}

impl Display {
    /// This display's workspaces with windows, as it goes: each keeps
    /// the home it had, or takes this display as its home.
    fn leave(self) -> impl Iterator<Item = Strip> {
        let key = self.key;
        self.workspaces.into_iter().filter(|s| !s.is_empty()).map(move |mut s| {
            s.set_home(Some(s.home().unwrap_or(key)));
            s
        })
    }

    /// Take out the workspaces with windows whose home `goes`; the one
    /// shown stays shown if it stays, and the empty one last stays. If the
    /// one shown goes, one with windows is shown while there is one. The one
    /// shown before is still known, unless it goes or is the one shown now.
    fn release(&mut self, goes: impl Fn(u64) -> bool) -> Vec<Strip> {
        let leaves = |s: &Strip| !s.is_empty() && s.home().is_some_and(&goes);
        let before = count_leaving(&self.workspaces[..self.active], leaves);
        let out_shown = leaves(&self.workspaces[self.active]);
        let previous = self.previous_after_release(leaves);
        let (out, kept) = std::mem::take(&mut self.workspaces).into_iter().partition(leaves);
        self.workspaces = kept;
        self.active = adjusted_active(&self.workspaces, self.active - before, out_shown);
        self.previous = previous.filter(|p| *p != self.active);
        out
    }

    fn previous_after_release(&self, leaves: impl Fn(&Strip) -> bool) -> Option<usize> {
        self.previous
            .filter(|&p| !leaves(&self.workspaces[p]))
            .map(|p| p - count_leaving(&self.workspaces[..p], leaves))
    }

    /// Take `strip` in, before the empty workspace last, filling this
    /// display's area; it is home if it belongs here, and shown if the
    /// workspace shown is empty. The last workspace is always empty, so
    /// one shown that is not empty is before it, and keeps its index.
    fn receive(&mut self, mut strip: Strip) {
        if strip.home() == Some(self.key) {
            strip.set_home(None);
        }
        let area = &self.workspaces[0];
        strip.reframe(area.viewport(), area.gap());
        let at = self.workspaces.len() - 1;
        let shown_empty = self.workspaces[self.active].is_empty();
        self.workspaces.insert(at, strip);
        // The empty one last moved on by one.
        self.previous = self.previous.map(|p| p + usize::from(p == at));
        if shown_empty {
            self.active = at;
        }
    }
}

fn count_leaving(strips: &[Strip], leaves: impl Fn(&Strip) -> bool) -> usize {
    strips.iter().filter(|s| leaves(s)).count()
}

fn adjusted_active(workspaces: &[Strip], base: usize, out_shown: bool) -> usize {
    let active = base.min(workspaces.len() - 1);
    if out_shown && workspaces[active].is_empty() {
        workspaces[..active]
            .iter()
            .rposition(|s| !s.is_empty())
            .unwrap_or(active)
    } else {
        active
    }
}

/// At least one display, at most [`MAX_DISPLAYS`], each key once.
pub(super) fn check(displays: &[(u64, Strip)]) -> Result<(), String> {
    if displays.is_empty() {
        return Err("displays needs KEY X Y W H GAP for each display".into());
    }
    if displays.len() > MAX_DISPLAYS {
        return Err(format!("at most {MAX_DISPLAYS} displays"));
    }
    for (at, (key, _)) in displays.iter().enumerate() {
        if displays[..at].iter().any(|(k, _)| k == key) {
            return Err(format!("display key {key} twice"));
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "layout_displays_tests.rs"]
mod tests;
