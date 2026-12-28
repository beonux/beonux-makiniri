// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Displays and their workspaces, as niri has them.
//!
//! **Data.** A [`Layout`] is the displays, left to right, and which one has
//! the focus. A display is its key (the platform's name for it, kept
//! across display changes), its area and gap, its workspaces top to bottom
//! (one [`Strip`] each) and which workspace it shows. Every display's list
//! ends in an empty workspace, and no other workspace is empty unless it
//! is the one shown: `tidy` restores both after every change. A window is
//! in exactly one strip.

use crate::{Rect, Strip, WindowId};
use aside::Aside;
use away::Away;
pub use centre::Options;
use display::Display;
pub use outline::Outline;
pub use spaces::Space;

/// The most displays a layout holds.
pub const MAX_DISPLAYS: usize = 16;

/// The windows shown, each with its frame, and the windows on workspaces
/// not shown, each with its display.
pub type Frames = (Vec<(WindowId, Rect)>, Vec<(WindowId, usize)>);

/// Every display, its workspaces, and the focus.
#[derive(Clone, Debug)]
pub struct Layout {
    displays: Vec<Display>,
    focus: usize,
    /// Windows on another macOS Desktop, out of every strip.
    aside: Vec<Aside>,
    /// Windows put away by the person, out of every strip.
    away: Vec<Away>,
    /// niri's options for the whole layout.
    options: Options,
    /// niri's named workspaces: the first display's top workspaces, in
    /// order.
    names: Vec<String>,
    /// The window focused before the one focused now, for niri's
    /// focus-window-previous.
    before: Option<WindowId>,
}

impl Layout {
    /// One display, key 0, with one empty workspace.
    #[must_use]
    pub fn new(strip: Strip) -> Self {
        Self {
            displays: vec![Display::new(strip, 0)],
            focus: 0,
            aside: Vec::new(),
            away: Vec::new(),
            options: Options::default(),
            names: Vec::new(),
            before: None,
        }
    }

    /// Add a display right of the others, keyed one past the largest key.
    ///
    /// # Errors
    ///
    /// When the layout already has `MAX_DISPLAYS`.
    pub fn add_display(&mut self, strip: Strip) -> Result<(), String> {
        if self.displays.len() >= MAX_DISPLAYS {
            return Err(format!("at most {MAX_DISPLAYS} displays"));
        }
        let key = self.displays.iter().map(|d| d.key + 1).max().unwrap_or(0);
        self.displays.push(Display::new(strip, key));
        self.tidy();
        Ok(())
    }

    /// How many windows the layout holds.
    #[must_use]
    pub fn windows(&self) -> usize {
        self.strips().map(Strip::windows).sum::<usize>() + self.aside.len() + self.away_ids().count()
    }

    /// How many displays, and how many workspaces display `at` has.
    #[must_use]
    pub fn shape(&self, at: usize) -> (usize, usize) {
        (
            self.displays.len(),
            self.displays.get(at).map_or(0, |d| d.workspaces.len()),
        )
    }

    /// The strip the focus is on.
    #[must_use]
    pub fn current(&self) -> &Strip {
        self.displays[self.focus].shown()
    }

    /// The focused display's shown workspace, from 0, and how many it
    /// has: the empty one kept at the end counts only while it is shown.
    #[must_use]
    pub fn workspace_place(&self) -> (usize, usize) {
        let display = &self.displays[self.focus];
        let count = display.workspaces.len();
        (display.active, count - usize::from(display.active + 1 < count))
    }

    /// The strip the focus is on, to change.
    pub fn current_mut(&mut self) -> &mut Strip {
        self.displays[self.focus].shown_mut()
    }

    /// The focused window, if any.
    #[must_use]
    pub fn focused(&self) -> Option<WindowId> {
        self.current().focused()
    }

    /// The window that has the focus on display `at`, or would have it if
    /// the focus went there.
    #[must_use]
    pub fn focused_on(&self, at: usize) -> Option<WindowId> {
        self.displays.get(at)?.shown().focused()
    }

    /// Open `window` on display `display`'s shown workspace; a window the
    /// layout already holds, on any display or workspace, stays where it is.
    ///
    /// # Errors
    ///
    /// When there is no such display.
    pub fn open(&mut self, window: WindowId, display: usize) -> Result<(), String> {
        if self.strips().any(|s| s.contains(window)) {
            return Ok(());
        }
        if self.is_aside(window) {
            self.put_back(window);
            return Ok(());
        }
        if self.away_ids().any(|w| w == window) {
            self.bring_back(window);
            return Ok(());
        }
        let tabbed = self.options.tabbed;
        let target = self.displays.get_mut(display).ok_or("no such display")?;
        let strip = target.shown_mut();
        strip.open(window); // a column of its own, focused
        if tabbed {
            strip.toggle_tabbed();
        }
        target.tidy();
        Ok(())
    }

    /// Close `window`, wherever it is.
    pub fn close(&mut self, window: WindowId) {
        self.drop_aside(window);
        self.drop_away(window);
        if let Some(strip) = self.strip_of(window) {
            strip.close(window);
        }
        self.tidy();
    }

    /// Focus `window`: its display, its workspace, its column and row.
    /// One put away comes back first.
    pub fn focus(&mut self, window: WindowId) {
        self.bring_back(window);
        let found = self.displays.iter().enumerate().find_map(|(d, display)| {
            display
                .workspaces
                .iter()
                .position(|s| s.contains(window))
                .map(|w| (d, w))
        });
        if let Some((d, w)) = found {
            self.focus = d;
            self.displays[d].show(w);
            self.displays[d].shown_mut().focus(window);
            self.tidy();
        }
    }

    /// Every window the layout holds, on any display or workspace.
    pub fn ids(&self) -> impl Iterator<Item = WindowId> + '_ {
        self.strips().flat_map(Strip::ids)
    }

    /// Bring `window` to the focused display's shown workspace, as a new
    /// column right of the focus, and focus it (plan P1.14, "Bring here").
    /// A window already there is only focused.
    pub fn bring(&mut self, window: WindowId) {
        if !self.current().contains(window) && self.ids().any(|id| id == window) {
            self.close(window);
            self.displays[self.focus].shown_mut().open(window);
        }
        self.focus(window);
    }

    /// `fill ID`: window ID's column takes its whole screen, edge to edge.
    pub fn fill(&mut self, window: WindowId) {
        if let Some(strip) = self.strip_of(window) {
            strip.fill_edges(window);
        }
        self.tidy();
    }

    /// Whether `frame`, read back from `window`, covers its screen.
    pub fn fills(&mut self, window: WindowId, frame: Rect) -> bool {
        self.strip_of(window).is_some_and(|strip| strip.fills(frame))
    }

    /// `move-onto ID OTHER`: window ID's column goes where window OTHER's
    /// column is, both on one workspace.
    pub fn move_onto(&mut self, window: WindowId, other: WindowId) {
        if let Some(strip) = self.strip_of(window) {
            strip.move_onto(window, other);
        }
        self.tidy();
    }

    /// The strip holding `window`, to change.
    pub fn strip_of(&mut self, window: WindowId) -> Option<&mut Strip> {
        self.displays
            .iter_mut()
            .flat_map(|d| d.workspaces.iter_mut())
            .find(|s| s.contains(window))
    }

    /// Focus the next column, or past the strip's end the nearest one of
    /// the display beside;
    /// from a floating window, the column focused before. A pinned window
    /// is past the end of its side.
    pub fn focus_column(&mut self, left: bool) {
        let beside = self.beside(left);
        let pin = self.current().pinned().filter(|(_, side)| *side == left);
        let on_pin = pin.is_some_and(|(window, _)| self.focused() == Some(window));
        if self.current().on_loose() && !(on_pin && beside.is_some()) {
            self.current_mut().switch_layer();
            return;
        }
        if let Some((window, _)) = pin.filter(|_| !on_pin && self.current().at_end(left)) {
            return self.current_mut().focus(window);
        }
        match beside {
            Some(next) if on_pin || self.current().at_end(left) => self.enter(next, left),
            _ if left => self.current_mut().focus_left(),
            _ => self.current_mut().focus_right(),
        }
    }

    /// Show the workspace above (`up`) or below on the focused display.
    pub fn switch_workspace(&mut self, up: bool) {
        let display = &mut self.displays[self.focus];
        display.show(Self::step(display.active, up, display.workspaces.len()));
        display.tidy();
    }

    /// niri's focus-workspace-previous: show the workspace shown before
    /// this one on the focused display, if it is still there.
    pub fn focus_workspace_previous(&mut self) {
        let display = &mut self.displays[self.focus];
        if let Some(to) = display.previous {
            display.show(to);
        }
        display.tidy();
    }

    /// niri's move-workspace-up and down: move the shown workspace one
    /// place up or down the focused display's list, and keep showing it.
    pub fn move_workspace(&mut self, up: bool) {
        let display = &mut self.displays[self.focus];
        let from = display.active;
        let to = Self::step(from, up, display.workspaces.len());
        display.workspaces.swap(from, to);
        display.active = to;
        display.previous = display.previous.map(|p| if p == to { from } else { p });
        display.tidy();
    }

    /// Move the focused column to the workspace above or below, and follow.
    pub fn move_to_workspace(&mut self, up: bool) {
        let display = &mut self.displays[self.focus];
        let to = Self::step(display.active, up, display.workspaces.len());
        if to == display.active {
            return;
        }
        display.take_along(to);
    }

    /// niri's move-column-to-workspace N: move the focused column to
    /// workspace `number` (from 1) on this display, and follow.
    pub fn move_to_workspace_number(&mut self, number: usize) {
        let display = &mut self.displays[self.focus];
        let to = number.clamp(1, display.workspaces.len()) - 1;
        if to == display.active {
            return;
        }
        display.take_along(to);
    }

    /// Which display has the focus, also when nothing is open there.
    #[must_use]
    pub fn display_in_use(&self) -> usize {
        self.focus
    }

    /// Focus the display left or right of this one.
    pub fn focus_display(&mut self, left: bool) {
        self.focus = self.beside(left).unwrap_or(self.focus);
    }

    /// Move the focused column to the display beside, and follow; a stack
    /// too tall for that display, every row at least a point, stays.
    pub fn move_to_display(&mut self, left: bool) {
        let Some(to) = self.beside(left) else { return };
        if !self.displays[to].shown().holds_focused(self.current()) {
            return;
        }
        if !self.current().is_empty() {
            let (area, group) = (self.current().viewport(), self.current_mut().take_focus());
            self.displays[to].shown_mut().put_group(group, area);
            self.focus = to;
        }
        self.tidy();
    }

    /// The shown windows' frames, and the hidden windows with their display.
    #[must_use]
    pub fn frames(&self) -> Frames {
        let mut shown = Vec::new();
        self.each_shown(|window, rect| shown.push((window, rect)));
        (shown, self.hidden().collect())
    }

    /// Call `each` with each window shown and its frame, display by
    /// display; nothing is allocated.
    pub fn each_shown(&self, mut each: impl FnMut(WindowId, Rect)) {
        for display in &self.displays {
            display.shown().each_frame(&mut each);
        }
    }

    /// Call `each` with each window shown, its display's index, and its
    /// frame, or `None` where it is parked (see [`Strip::each_placed`]).
    pub fn each_placed(&self, mut each: impl FnMut(usize, WindowId, Option<Rect>)) {
        for (at, display) in self.displays.iter().enumerate() {
            display.shown().each_placed(|window, rect| each(at, window, rect));
        }
    }

    /// Each window on a workspace not shown, or in a tabbed column out of
    /// sight, with its display's index.
    pub fn hidden(&self) -> impl Iterator<Item = (WindowId, usize)> + '_ {
        self.displays.iter().enumerate().flat_map(|(at, d)| {
            let away = d
                .workspaces
                .iter()
                .enumerate()
                .filter(move |(w, _)| *w != d.active)
                .flat_map(move |(_, s)| s.ids().map(move |id| (id, at)));
            away.chain(d.shown().tabbed_away().map(move |id| (id, at)))
        })
    }

    /// Every window as display, workspace and column (each from 0), for
    /// niri's overview: what it shows and what a click on it focuses.
    pub fn places(&self) -> impl Iterator<Item = [usize; 4]> + '_ {
        self.displays.iter().enumerate().flat_map(|(d, display)| {
            display
                .workspaces
                .iter()
                .enumerate()
                .flat_map(move |(w, strip)| strip.places().map(move |(c, id)| [d, w, c, id.0 as usize]))
        })
    }

    /// Every window in a workspace with its display and workspace, both
    /// from 0, and each workspace's floating windows after its tiled
    /// ones: what a bar and a dock show.
    pub fn homes(&self) -> impl Iterator<Item = (usize, usize, WindowId)> + '_ {
        self.displays.iter().enumerate().flat_map(|(d, display)| {
            let strips = display.workspaces.iter().enumerate();
            strips.flat_map(move |(w, strip)| strip.ids().map(move |id| (d, w, id)))
        })
    }

    /// Each tabbed column shown, as [`Strip::tab_bars`] gives it.
    pub fn tabs(&self) -> impl Iterator<Item = (WindowId, usize, usize)> + '_ {
        self.displays.iter().flat_map(|d| d.shown().tab_bars())
    }

    /// Check every strip, the workspace rules, and that no window is in
    /// two places.
    ///
    /// # Errors
    ///
    /// The first rule that does not hold.
    pub fn check(&self) -> Result<(), String> {
        if self.focus >= self.displays.len() {
            return Err(format!("focus on display {} of {}", self.focus, self.displays.len()));
        }
        for (at, d) in self.displays.iter().enumerate() {
            if d.active >= d.workspaces.len() {
                return Err(format!(
                    "display {at} shows workspace {} of {}",
                    d.active,
                    d.workspaces.len()
                ));
            }
            if d.workspaces.last().is_some_and(|s| !s.is_empty()) {
                return Err(format!("display {at} has no empty workspace last"));
            }
            let last = d.workspaces.len() - 1;
            let kept = (0..last).find(|w| *w != d.active && d.workspaces[*w].is_empty());
            if let Some(w) = kept {
                return Err(format!("display {at} keeps empty workspace {w}"));
            }
            d.workspaces.iter().try_for_each(Strip::check)?;
        }
        let held = self
            .strips()
            .flat_map(Strip::ids)
            .chain(self.aside_ids())
            .chain(self.away_ids());
        let mut ids: Vec<u32> = held.map(|id| id.0).collect();
        ids.sort_unstable();
        match ids.windows(2).find(|p| p[0] == p[1]) {
            Some(p) => Err(format!("window {} is in two places", p[0])),
            None => Ok(()),
        }
    }

    fn strips(&self) -> impl Iterator<Item = &Strip> {
        self.displays.iter().flat_map(|d| d.workspaces.iter())
    }

    fn tidy(&mut self) {
        let named = self.names.len();
        for (index, display) in self.displays.iter_mut().enumerate() {
            display.named = if index == 0 { named } else { 0 };
            display.tidy();
        }
        let centre = self.options.centre;
        self.displays
            .iter_mut()
            .flat_map(|d| d.workspaces.iter_mut())
            .for_each(|s| s.keep_centre(centre));
    }

    fn beside(&self, left: bool) -> Option<usize> {
        if left {
            self.focus.checked_sub(1)
        } else {
            Some(self.focus + 1).filter(|n| *n < self.displays.len())
        }
    }

    fn step(at: usize, up: bool, len: usize) -> usize {
        if up {
            at.saturating_sub(1)
        } else {
            (at + 1).min(len - 1)
        }
    }
}

#[path = "layout_aside.rs"]
mod aside;

#[path = "layout_away.rs"]
mod away;

#[path = "layout_display.rs"]
mod display;

#[path = "layout_displays.rs"]
mod displays;

#[path = "layout_outline.rs"]
mod outline;

#[path = "layout_centre.rs"]
mod centre;

#[path = "layout_names.rs"]
mod names;

#[path = "layout_spaces.rs"]
mod spaces;

#[path = "layout_recent.rs"]
mod recent;

#[cfg(test)]
#[path = "layout_tests.rs"]
mod tests;
