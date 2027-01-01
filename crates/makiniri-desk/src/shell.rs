// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the shell is told, and what it asks for.

use crate::Desk;
use crate::desk::whole;
use makiniri_ipc::{Action, Key, Output, Shape, State, Which, Window, Workspace};
use makiniri_layout::WindowId;
use std::collections::BTreeMap;

/// What only the host can do.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    /// End the session.
    Quit,
    /// Read the config file again.
    Reload,
    /// Turn every screen on, or off.
    Screens(bool),
    /// Change a screen, by its name.
    ShapeScreen(String, Shape),
    /// Write a picture of a window to a new file, with the pointer or not.
    Shoot(u32, String, bool),
    /// Ask these windows to close. Each may ask the person first.
    Close(Vec<u32>),
    /// Something of the keyboard: a key, or the next layout.
    Keyboard(Key),
    /// Start an agent beside this window.
    Agent(u32),
    /// Tell the program of this window what a person chose.
    Tell(u32, &'static str),
    /// A person accepts what the lead of a cluster made: tell its program,
    /// and close the windows that were only there for it.
    Commit {
        /// The window that stays.
        lead: u32,
        /// Those that go.
        close: Vec<u32>,
    },
}

impl Desk {
    /// Do what a program asks. What is left for the host comes back.
    ///
    /// # Errors
    ///
    /// Why it cannot be done, for the program; nothing changes then.
    pub fn act(&mut self, action: &Action) -> Result<Option<Effect>, String> {
        if let Some(effect) = self.host_effect(action) {
            return effect.map(Some);
        }
        if let Some(result) = self.act_on_work(action) {
            return result;
        }
        self.act_on_desk(action).map(|()| None)
    }

    fn act_on_desk(&mut self, action: &Action) -> Result<(), String> {
        if let Some(result) = self.shape_window(action) {
            return result;
        }
        match action {
            Action::MoveWorkspace { index, which } => self.move_workspace(*index, which.as_ref()),
            Action::NameWorkspace { name, which } => self.name_workspace(name.as_deref(), which.as_ref()),
            Action::ReduceMotion(on) => {
                self.still = *on;
                Ok(())
            }
            _ => self.look(action),
        }
    }

    fn host_effect(&self, action: &Action) -> Option<Result<Effect, String>> {
        match action {
            Action::Quit => Some(Ok(Effect::Quit)),
            Action::Reload => Some(Ok(Effect::Reload)),
            Action::ShapeScreen(name, shape) => Some(Ok(Effect::ShapeScreen(name.clone(), *shape))),
            Action::Screens(on) => Some(Ok(Effect::Screens(*on))),
            Action::Keyboard(key) => Some(Ok(Effect::Keyboard(*key))),
            _ => self.window_effect(action),
        }
    }

    fn window_effect(&self, action: &Action) -> Option<Result<Effect, String>> {
        match action {
            Action::CloseWindow(id) => Some(self.meant(*id).map(|id| Effect::Close(vec![id]))),
            Action::ShootWindow { id, path, pointer } => {
                Some(self.meant(*id).map(|id| Effect::Shoot(id, path.clone(), *pointer)))
            }
            _ => None,
        }
    }

    fn shape_window(&mut self, action: &Action) -> Option<Result<(), String>> {
        match action {
            Action::FocusWindow(id) => Some(self.window(*id).map(|id| self.focus(id))),
            Action::Width(size) => Some(self.size_column(true, *size)),
            Action::WidthBy(size) => Some(self.size_column(false, *size)),
            Action::Full(id) => Some(self.fill(*id)),
            Action::Float(id) => Some(self.meant(*id).map(|id| self.pop_out(id))),
            _ => None,
        }
    }

    fn act_on_work(&mut self, action: &Action) -> Option<Result<Option<Effect>, String>> {
        match action {
            Action::SetStatus { id, status, role } => Some(self.set_window_status(*id, status, role.as_deref())),
            Action::AcknowledgeStatus(id) => Some(self.acknowledge_window(*id)),
            Action::WindowAction { id, name } => Some(self.window(*id).and_then(|id| self.take(id, name))),
            Action::ClusterAction { id, name } => Some(self.window(*id).and_then(|id| self.take_all(id, name))),
            _ => None,
        }
    }

    fn set_window_status(&mut self, id: u64, status: &str, role: Option<&str>) -> Result<Option<Effect>, String> {
        let id = self.window(id)?;
        self.say(id, status, role)?;
        Ok(None)
    }

    fn acknowledge_window(&mut self, id: u64) -> Result<Option<Effect>, String> {
        let id = self.window(id)?;
        self.acknowledge(id);
        Ok(None)
    }

    /// Give the column in use this share of its screen, or so much more.
    fn size_column(&mut self, whole: bool, size: f64) -> Result<(), String> {
        let name = if whole { "share" } else { "width-by" };
        self.command(&[name, &size.to_string()])
    }

    /// Show another part of the desk, or see it in another way.
    fn look(&mut self, action: &Action) -> Result<(), String> {
        match action {
            Action::Overview(open) => self.set_overview(open.unwrap_or(!self.overview)),
            Action::ShowApp(id) => return self.show_app_of(*id),
            Action::StepView { up } => self.step_view(*up),
            Action::FocusColumn { left } => self.layout.focus_column(*left),
            Action::StepWorkspace { up } => {
                self.aside.wanted = false;
                self.layout.switch_workspace(*up);
            }
            _ => return self.look_elsewhere(action),
        }
        Ok(())
    }

    fn look_elsewhere(&mut self, action: &Action) -> Result<(), String> {
        match action {
            Action::WorkspaceBefore => {
                self.aside.wanted = false;
                self.layout.focus_workspace_previous();
            }
            Action::FocusWorkspace(which) => {
                self.workspace(Some(which)).and_then(|n| self.layout.go_to(n))?;
            }
            Action::FocusMonitor(name) => {
                let key = self.screen_key(name).ok_or("no such output")?;
                self.layout.go_to_display(key)?;
            }
            // `Action::ShowDesktop`: `act` sends nothing else here.
            _ => self.set_aside(!self.is_aside()),
        }
        Ok(())
    }

    /// Show the windows of the app of this window, or of the one in use.
    fn show_app_of(&mut self, id: Option<u64>) -> Result<(), String> {
        if let Some(id) = id {
            let id = self.window(id)?;
            // Another app than the one that is shown: go over to it, do not end.
            if self.windows.get(&id).map(|w| &w.app) != self.only.as_ref() {
                self.only = None;
            }
            self.focus(id);
        }
        self.show_app();
        Ok(())
    }

    /// Let this window, or the one in use, fill its screen, or no longer.
    fn fill(&mut self, id: Option<u64>) -> Result<(), String> {
        if let Some(id) = id {
            let id = self.window(id)?;
            self.focus(id);
        }
        self.toggle_full();
        Ok(())
    }

    fn window(&self, id: u64) -> Result<u32, String> {
        let known = u32::try_from(id).ok().filter(|id| self.windows.contains_key(id));
        known.ok_or_else(|| "no such window".into())
    }

    /// This window, or the one with the focus.
    fn meant(&self, id: Option<u64>) -> Result<u32, String> {
        match id {
            Some(id) => self.window(id),
            None => self.focused().ok_or_else(|| "no window has the focus".into()),
        }
    }

    /// The number of the workspace meant, or of the one in use. A place
    /// is on the screen in use, and one past its last means the last.
    fn workspace(&self, which: Option<&Which>) -> Result<u64, String> {
        let used = self.layout.spaces().find(|s| s.focused);
        let found = match which {
            None => used,
            Some(which) => self.find_workspace(which, used.map(|s| s.key)),
        };
        found.map(|s| s.number).ok_or_else(|| "no such workspace".into())
    }

    fn find_workspace(&self, which: &Which, key: Option<u64>) -> Option<makiniri_layout::Space<'_>> {
        match which {
            Which::Id(id) => self.layout.spaces().find(|s| s.number == *id),
            Which::Name(name) => self.layout.spaces().find(|s| s.name == Some(name)),
            Which::Index(at) => self.workspace_at(key, *at),
        }
    }

    fn workspace_at(&self, key: Option<u64>, at: u64) -> Option<makiniri_layout::Space<'_>> {
        self.layout
            .spaces()
            .filter(|s| Some(s.key) == key)
            .take_while(|s| s.place == 0 || (s.place as u64) < at)
            .last()
    }

    /// Move a workspace to a place on its screen, counted from 1. The
    /// focus goes with it.
    fn move_workspace(&mut self, index: u64, which: Option<&Which>) -> Result<(), String> {
        self.workspace(which).and_then(|n| self.layout.go_to(n))?;
        let to = usize::try_from(index.max(1) - 1).unwrap_or(usize::MAX);
        loop {
            let from = self.layout.workspace_place().0;
            if from != to {
                self.layout.move_workspace(to < from);
            }
            // The layout keeps an empty workspace last, so the end may
            // come before `to`.
            if self.layout.workspace_place().0 == from {
                return Ok(());
            }
        }
    }

    /// Name a workspace, or take its name. The layout names the top ones
    /// of the first screen, without a hole between them.
    fn name_workspace(&mut self, name: Option<&str>, which: Option<&Which>) -> Result<(), String> {
        let place = self.first_screen_place(which)?;
        let mut names = self.layout.names().to_vec();
        Self::edit_workspace_name(&mut names, place, name)?;
        self.layout.rename(names)
    }

    fn first_screen_place(&self, which: Option<&Which>) -> Result<usize, String> {
        let number = self.workspace(which)?;
        let first = self.layout.keys().next();
        self.layout
            .spaces()
            .find(|s| s.number == number && Some(s.key) == first)
            .map(|s| s.place)
            .ok_or_else(|| "only the first screen has names".into())
    }

    fn edit_workspace_name(names: &mut Vec<String>, place: usize, name: Option<&str>) -> Result<(), String> {
        match name {
            Some(name) => Self::set_workspace_name(names, place, name),
            None => Self::clear_workspace_name(names, place),
        }
    }

    fn set_workspace_name(names: &mut Vec<String>, place: usize, name: &str) -> Result<(), String> {
        match place.cmp(&names.len()) {
            core::cmp::Ordering::Less => names[place] = name.into(),
            core::cmp::Ordering::Equal => names.push(name.into()),
            core::cmp::Ordering::Greater => return Err("name the workspaces above it first".into()),
        }
        Ok(())
    }

    fn clear_workspace_name(names: &mut Vec<String>, place: usize) -> Result<(), String> {
        if place + 1 == names.len() {
            names.truncate(place);
        } else if place < names.len() {
            return Err("names below it would move".into());
        }
        Ok(())
    }

    /// All there is to tell the shell.
    #[must_use]
    pub fn state(&self) -> State {
        State {
            outputs: self.screens.iter().chain(&self.dark).map(output).collect(),
            workspaces: self.told_workspaces(),
            windows: self.told_windows(),
            corners: self.corners(),
            overview: self.overview,
            pill: self.pill(),
        }
    }

    fn told_workspaces(&self) -> Vec<Workspace> {
        let keys: Vec<u64> = self.layout.keys().collect();
        let here = |key| {
            let at = keys.iter().position(|k| *k == key);
            at.and_then(|at| self.screens.get(self.shown_as(at))).map(|s| &s.name)
        };
        let spaces = self.layout.spaces();
        spaces
            .filter_map(|s| {
                Some(Workspace {
                    id: s.number,
                    index: s.place as u64 + 1,
                    name: s.name.map(str::to_owned),
                    output: here(s.key)?.clone(),
                    active: s.shown,
                    focused: s.focused,
                    window: s.window.map(|w| u64::from(w.0)),
                })
            })
            .collect()
    }

    /// Where each window that is seen stands on its screen; none does in the
    /// overview, nor while the desktop is shown.
    fn corners(&self) -> BTreeMap<u64, (i32, i32)> {
        let away = self.overview || self.aside.wanted;
        let screens = (0..self.screens.len()).filter(|_| !away);
        let seen = screens.flat_map(|at| {
            // One row is told from the screen in use, as its workspace is.
            let from = if self.layout.in_row() { self.screen_in_use() } else { at };
            let [left, top, ..] = self.screens[from].area;
            let shown = self.shown_on(at).into_iter();
            shown.map(move |(id, [x, y, ..])| (u64::from(id), (x - left, y - top)))
        });
        seen.collect()
    }

    fn told_windows(&self) -> Vec<Window> {
        let focused = self.focused();
        let homes = self.homes();
        let places = self.places();
        // A window on another workspace or behind one that fills the screen
        // keeps its size, and who asks for it must not hear 0.
        let mut sizes = BTreeMap::new();
        self.layout.each_everywhere(|_, _, WindowId(id), rect| {
            let [_, _, w, h] = whole(rect);
            sizes.insert(id, (w, h));
        });
        sizes.extend(self.shown().into_iter().map(|(id, [_, _, w, h])| (id, (w, h))));
        let windows = self.windows.iter();
        windows
            .map(|(id, told)| Window {
                id: u64::from(*id),
                title: told.title.clone(),
                app: told.app.clone(),
                pid: told.pid,
                workspace: homes.get(id).copied(),
                focused: Some(*id) == focused,
                place: places.get(id).copied(),
                size: sizes.get(id).copied().unwrap_or_else(|| self.last_size(*id)),
                mark: self.mark(*id),
            })
            .collect()
    }

    /// Each window's workspace, by number. One put away has none.
    pub(crate) fn homes(&self) -> BTreeMap<u32, u64> {
        let keys: Vec<u64> = self.layout.keys().collect();
        let spaces = self.layout.spaces().map(|s| ((s.key, s.place), s.number));
        let numbers: BTreeMap<(u64, usize), u64> = spaces.collect();
        let homes = self.layout.homes();
        homes
            .filter_map(|(d, w, id)| numbers.get(&(keys[d], w)).map(|n| (id.0, *n)))
            .collect()
    }

    /// Each tiled window's column and row, from 1.
    pub(crate) fn places(&self) -> BTreeMap<u32, (u64, u64)> {
        let mut all = BTreeMap::new();
        let mut before = ([usize::MAX; 3], 0);
        for [d, w, column, id] in self.layout.places() {
            let row = if before.0 == [d, w, column] { before.1 + 1 } else { 1 };
            before = ([d, w, column], row);
            all.extend(u32::try_from(id).map(|id| (id, (column as u64 + 1, row))));
        }
        all
    }
}

fn output(s: &crate::Screen) -> Output {
    Output {
        name: s.name.clone(),
        make: s.make.clone(),
        model: s.model.clone(),
        serial: s.serial.clone(),
        modes: s.modes.clone(),
        mode: s.mode,
        area: s.area,
        scale: s.scale,
        turn: s.turn,
    }
}

#[cfg(test)]
#[path = "shell_tests.rs"]
pub(crate) mod tests;
