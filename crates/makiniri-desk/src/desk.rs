// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Screens and windows, and where each window goes.

use crate::{Look, cluster::Kept, glide::Glide, motion::Door, part::Aside, pill::Asked};
use makiniri_layout::{Layout, Rect, Strip, Width, WindowId, actions};
use std::collections::BTreeMap;

/// One screen, in the units windows are placed in.
#[derive(Clone, Debug, PartialEq)]
pub struct Screen {
    /// Its connector, such as `eDP-1`.
    pub name: String,
    /// Who made it.
    pub make: String,
    /// Which one.
    pub model: String,
    /// What tells it from another of the same kind.
    pub serial: Option<String>,
    /// What it can show: width, height and rate, in pixels and thousandths
    /// of a hertz, and whether it prefers this.
    pub modes: Vec<(i32, i32, i32, bool)>,
    /// Which of them it shows; none while it is off.
    pub mode: Option<usize>,
    /// Left, top, width and height among the screens.
    pub area: [i32; 4],
    /// The part of `area` that no bar and no dock takes.
    pub free: [i32; 4],
    /// Pixels to a unit.
    pub scale: f64,
    /// How it is turned: a place in [`makiniri_ipc::TURNS`].
    pub turn: u8,
}

/// What a window says of itself.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Told {
    /// Its title.
    pub title: String,
    /// Its program's name, as desktop files have it.
    pub app: String,
    /// Its program's process.
    pub pid: Option<i32>,
}

/// Screens, windows and the layout that places them.
#[derive(Clone, Debug)]
pub struct Desk {
    pub(crate) layout: Layout,
    pub(crate) screens: Vec<Screen>,
    pub(crate) windows: BTreeMap<u32, Told>,
    pub(crate) kept: BTreeMap<u32, Kept>,
    /// Floating windows that a bar left too little room, and what they had.
    pub(crate) squeezed: BTreeMap<u32, crate::squeeze::Before>,
    /// The person wants no movement.
    pub(crate) still: bool,
    /// Windows on their way to a new place.
    pub(crate) gliding: Glide,
    /// The name of every screen seen; its place here plus one is its key,
    /// so a screen that returns finds its workspaces again.
    names: Vec<String>,
    last: u32,
    pub(crate) gap: f64,
    pub(crate) look: Look,
    /// Screens that are off.
    pub(crate) dark: Vec<Screen>,
    /// All windows are shown, small.
    pub(crate) overview: bool,
    /// Only the windows of this app are shown then.
    pub(crate) only: Option<String>,
    /// The way to the overview and back, and the time.
    pub(crate) zoom: (Door, u64),
    /// The windows are aside, and the desktop is seen.
    pub(crate) aside: Aside,
    /// The window put away that the keys are on, in the overview.
    pub(crate) marked: Option<u32>,
    /// What a person does that shows a pill.
    pub(crate) asked: Asked,
    pub(crate) share: Option<f64>,
    /// A person holds this window out of its column.
    pub(crate) lifted: Option<crate::float::Lift>,
    /// There is a program to start as an agent.
    pub(crate) agent: bool,
    /// The processes of agents that have no window yet, and the window that
    /// each was started for.
    pub(crate) started: BTreeMap<i32, u32>,
}

fn rect(area: [i32; 4]) -> Rect {
    let [x, y, w, h] = area.map(f64::from);
    Rect { x, y, w, h }
}

/// `rect` in whole units. Each edge is rounded, not the size, so that two
/// windows that touch still touch.
#[allow(clippy::cast_possible_truncation)] // a screen's units fit an i32
pub(crate) fn whole(rect: Rect) -> [i32; 4] {
    let at = |v: f64| v.round() as i32;
    let (left, top) = (at(rect.x), at(rect.y));
    [left, top, at(rect.x + rect.w) - left, at(rect.y + rect.h) - top]
}

impl Desk {
    /// A desk with no screen yet. Windows that open before the first one
    /// comes go to it. `gap` is the space between windows.
    #[must_use]
    pub fn new(gap: f64) -> Self {
        let nowhere = Rect {
            x: 0.0,
            y: 0.0,
            w: 1280.0,
            h: 800.0,
        };
        Self {
            layout: Layout::new(Strip::new(nowhere, gap)),
            screens: Vec::new(),
            windows: BTreeMap::new(),
            kept: BTreeMap::new(),
            squeezed: BTreeMap::new(),
            still: false,
            gliding: Glide::default(),
            names: Vec::new(),
            last: 0,
            gap,
            look: Look::default(),
            dark: Vec::new(),
            overview: false,
            only: None,
            zoom: Default::default(),
            aside: Aside::default(),
            marked: None,
            asked: Asked::default(),
            share: None,
            lifted: None,
            agent: false,
            started: BTreeMap::new(),
        }
    }

    /// Windows look like this from now on.
    pub fn set_look(&mut self, look: Look) {
        self.look = look;
    }

    /// The space between windows from now on, also between those that are
    /// there.
    ///
    /// # Errors
    ///
    /// A space that leaves no room for windows; nothing changes then.
    pub fn set_gap(&mut self, gap: f64) -> Result<(), String> {
        let before = std::mem::replace(&mut self.gap, gap);
        let done = self.set_screens(self.screens.clone());
        if done.is_err() {
            self.gap = before;
        }
        done
    }

    /// A new window takes this share of the screen from now on.
    pub fn set_share(&mut self, share: Option<f64>) {
        self.share = share;
    }

    /// The radius of a window's corners.
    #[must_use]
    pub fn radius(&self) -> i32 {
        self.small_radius()
    }

    /// These are the screens now. Windows of one that left go to another
    /// and return with it. With no screen left, every window waits.
    ///
    /// # Errors
    ///
    /// Two screens with one name, more than the layout takes, or no room
    /// left for windows on one; nothing changes then.
    pub fn set_screens(&mut self, mut screens: Vec<Screen>) -> Result<(), String> {
        screens.sort_by_key(|s| (s.area[0], s.area[1]));
        let before = self.floating_now();
        if !screens.is_empty() {
            let mut names = self.names.clone();
            let mut displays = Vec::new();
            for screen in &screens {
                let strip = Strip::checked(rect(screen.free), self.gap)?;
                displays.push((key(&mut names, &screen.name), strip));
            }
            let one_row = self.layout.options().across && crate::across::side_by_side(&screens);
            let arranged = if one_row {
                self.layout.rearrange_as_row(displays)
            } else {
                self.layout.rearrange(displays)
            };
            arranged?;
            self.names = names;
        }
        self.screens = screens;
        self.squeeze(before);
        Ok(())
    }

    /// These screens are there and off: the shell can turn them on.
    pub fn set_dark(&mut self, dark: Vec<Screen>) {
        self.dark = dark;
    }

    /// The screens, left to right.
    #[must_use]
    pub fn screens(&self) -> &[Screen] {
        &self.screens
    }

    /// Which screen holds this point, else the first.
    #[must_use]
    pub fn screen_at(&self, x: i32, y: i32) -> usize {
        let holds = |s: &Screen| {
            let [left, top, w, h] = s.area;
            (left..left + w).contains(&x) && (top..top + h).contains(&y)
        };
        self.screens.iter().position(holds).unwrap_or(0)
    }

    /// The screen in use, where the next window opens.
    #[must_use]
    pub fn screen_in_use(&self) -> usize {
        self.layout.display_in_use()
    }

    /// A person clicked a bar or the wallpaper at this point: its screen is
    /// the one in use.
    pub fn use_screen_at(&mut self, x: i32, y: i32) {
        let at = self.screens.get(self.screen_at(x, y));
        let key = at.and_then(|s| self.screen_key(&s.name));
        // Every screen has a display, so this finds one.
        let _ = key.map(|key| self.layout.go_to_display(key));
    }

    /// A window opened on screen `at`: its number.
    ///
    /// # Errors
    ///
    /// When there is no such screen.
    pub fn open(&mut self, told: Told, at: usize) -> Result<u32, String> {
        let id = self.last + 1;
        self.layout.open(WindowId(id), at)?;
        if let (Some(share), Some(strip)) = (self.share, self.layout.strip_of(WindowId(id))) {
            strip.set_width(WindowId(id), Width::Proportion(share));
        }
        Ok(self.added(told))
    }

    /// A window opened that floats: the dialog of `parent`, or a window
    /// of one fixed size.
    ///
    /// # Errors
    ///
    /// When there is no such screen, and no such parent.
    pub fn open_floating(
        &mut self,
        told: Told,
        parent: Option<u32>,
        size: (i32, i32),
        at: usize,
    ) -> Result<u32, String> {
        let id = self.last + 1;
        let size = (f64::from(size.0), f64::from(size.1));
        self.layout.float(WindowId(id), parent.map(WindowId), size, at)?;
        self.added(told);
        self.join(id, parent.unwrap_or(id));
        Ok(id)
    }

    fn added(&mut self, told: Told) -> u32 {
        self.overview = false;
        self.aside.wanted = false;
        self.last += 1;
        self.windows.insert(self.last, told);
        self.keep(self.last);
        self.last
    }

    /// A window closed.
    pub fn close(&mut self, id: u32) {
        self.layout.close(WindowId(id));
        self.windows.remove(&id);
        self.gliding.waits.remove(&id);
        self.forget(id);
    }

    /// A window says something new of itself. Back comes what it said before.
    pub fn tell(&mut self, id: u32, told: Told) -> Option<Told> {
        let old = self.windows.get_mut(&id)?;
        Some(std::mem::replace(old, told))
    }

    /// A window was clicked, or a dock asks for it: it has the focus. One
    /// put away comes back.
    pub fn focus(&mut self, id: u32) {
        self.aside.wanted = false;
        if self.is_away(id) {
            self.gliding.fresh.insert(id);
        }
        self.layout.focus(WindowId(id));
    }

    /// The window that has the focus.
    #[must_use]
    pub fn focused(&self) -> Option<u32> {
        self.layout.focused().map(|w| w.0)
    }

    /// The window leaves the screen and waits in the dock; its program goes
    /// on.
    pub fn put_away(&mut self, id: u32) {
        self.note_sizes();
        self.layout.put_away(WindowId(id));
    }

    /// The windows that wait in the dock, the first one first.
    #[must_use]
    pub fn away(&self) -> Vec<u32> {
        self.layout.away().map(|w| w.0).collect()
    }

    /// Run a command of the layout by its name, as a key binding does.
    ///
    /// # Errors
    ///
    /// No such command, or wrong words for it.
    pub fn command(&mut self, words: &[&str]) -> Result<(), String> {
        self.aside.wanted = false;
        actions::command(&mut self.layout, words)?;
        if words[0] == "row-across-screens" {
            return self.set_screens(self.screens.clone());
        }
        Ok(())
    }

    /// Every window that is on a screen, with its left, top, width and
    /// height. The others are to be hidden.
    #[must_use]
    pub fn shown(&self) -> Vec<(u32, [i32; 4])> {
        (0..self.screens.len()).flat_map(|at| self.shown_on(at)).collect()
    }

    /// Where a window is that rests at this place, or that a person holds
    /// out of it.
    fn held_at(&self, id: u32, [x, y, w, h]: [i32; 4]) -> [i32; 4] {
        let (across, down) = self.lifted.and_then(|lift| lift.of(id)).unwrap_or_default();
        [x + across, y + down, w, h]
    }

    /// The windows of screen `at`, as [`Desk::shown`] has them; one that
    /// fills the screen is alone there. A window
    /// that is scrolled out of view may have a place on the next screen;
    /// it is not to be seen or clicked there.
    #[must_use]
    pub fn shown_on(&self, at: usize) -> Vec<(u32, [i32; 4])> {
        let mut all = self.rest_on(at);
        if let Some((id, down)) = self.room_for_pill() {
            for (_, area) in all.iter_mut().filter(|(other, _)| *other == id) {
                area[1] += down;
            }
        }
        all
    }

    /// The same, but for the window that has gone down for its pill: here it
    /// is where it belongs.
    fn rest_on(&self, at: usize) -> Vec<(u32, [i32; 4])> {
        if let (Some(screen), Some(id)) = (self.screens.get(at), self.full_on(at)) {
            return vec![(id, screen.area)];
        }
        let mut all = Vec::new();
        self.layout.each_placed(|screen, window, place| {
            let place = place.map(|r| self.held_at(window.0, whole(r)));
            let place = place.filter(|area| self.is_on(at, screen, window.0, *area));
            all.extend(place.map(|area| (window.0, area)));
        });
        all
    }

    /// The screen a window is on, and the place where it belongs; none for one
    /// not shown.
    #[must_use]
    pub fn place_of(&self, id: u32) -> Option<(&Screen, [i32; 4])> {
        let on = |at| self.rest_on(at).into_iter().find(|(other, _)| *other == id);
        let (at, (_, area)) = (0..self.screens.len()).find_map(|at| Some((at, on(at)?)))?;
        // One that is on two screens belongs to the one with more of it.
        let at = if self.layout.in_row() { self.stands_on(area) } else { at };
        Some((&self.screens[at], area))
    }

    /// The key of the screen with this name.
    pub(crate) fn screen_key(&self, name: &str) -> Option<u64> {
        let at = self.names.iter().position(|n| n == name)?;
        Some(at as u64 + 1)
    }
}

/// The key of the screen `name`, noted in `names` if it is new.
fn key(names: &mut Vec<String>, name: &str) -> u64 {
    let known = names.iter().position(|n| n == name);
    let at = known.unwrap_or_else(|| {
        names.push(name.to_owned());
        names.len() - 1
    });
    at as u64 + 1
}

#[cfg(test)]
#[path = "desk_tests.rs"]
pub(crate) mod tests;
