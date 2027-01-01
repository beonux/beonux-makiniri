// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! niri's named workspaces: the config's `workspace "mail"` lines name
//! the first display's top workspaces, in order, and those are kept
//! even while empty. `workspace mail` shows one from any display and
//! `move-to-workspace mail` sends the focused column there; a number
//! still counts from the top of the focused display.

use super::Layout;
use crate::protocol::ordinal;

/// The most workspaces named.
pub const MAX_NAMES: usize = 9;

/// Names a workspace list can have.
fn valid(words: &[&str]) -> Result<(), String> {
    let fine = words.len() <= MAX_NAMES
        && words.iter().all(|w| w.parse::<usize>().is_err())
        && words.iter().enumerate().all(|(i, w)| !words[..i].contains(w));
    fine.then_some(())
        .ok_or_else(|| format!("workspace-names takes up to {MAX_NAMES} different names, none a number"))
}

impl Layout {
    /// The workspace names, top to bottom on the first display.
    #[must_use]
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// `workspace-names NAME…`: name the first display's top workspaces;
    /// none takes the names away. Workspaces newly named are added empty
    /// at the top, below any named already.
    ///
    /// # Errors
    /// More than nine names, one repeated, or one that is a number.
    pub fn set_names(&mut self, words: &[&str]) -> Result<(), String> {
        valid(words)?;
        insert_named_slots(&mut self.displays[0], self.names.len(), words.len());
        self.names = words.iter().map(|w| (*w).to_owned()).collect();
        self.tidy();
        Ok(())
    }

    /// Give the first display's top workspaces these names in place of the
    /// ones they have. No workspace is added, moved or closed for it.
    ///
    /// # Errors
    /// As for [`Layout::set_names`], or more names than workspaces.
    pub fn rename(&mut self, names: Vec<String>) -> Result<(), String> {
        valid(&names.iter().map(String::as_str).collect::<Vec<_>>())?;
        if names.len() > self.displays[0].workspaces.len() {
            return Err("more names than workspaces".into());
        }
        self.names = names;
        self.tidy();
        Ok(())
    }

    /// `workspace N|NAME`.
    ///
    /// # Errors
    /// Neither a number nor a name given.
    pub fn focus_workspace_word(&mut self, args: &[&str]) -> Result<(), String> {
        let (display, at) = self.resolve_workspace(args)?;
        if self.is_back_and_forth(display, at) {
            self.focus_workspace_previous();
            return Ok(());
        }
        self.focus = display;
        self.displays[display].show(at);
        self.tidy();
        Ok(())
    }

    // niri's workspace-auto-back-and-forth: the one shown asked for
    // again goes back to the one shown before it.
    fn is_back_and_forth(&self, display: usize, at: usize) -> bool {
        self.options.back_and_forth && display == self.focus && at == self.displays[display].active
    }

    fn resolve_workspace(&self, args: &[&str]) -> Result<(usize, usize), String> {
        // niri's focus-workspace N: past the last, the empty one at the end.
        Ok(match self.target(args)? {
            Target::Number(number) => (
                self.focus,
                number.clamp(1, self.displays[self.focus].workspaces.len()) - 1,
            ),
            Target::Named(at) => (0, at),
        })
    }

    /// `move-to-workspace N|NAME`: a named one may be on another display.
    ///
    /// # Errors
    /// Neither a number nor a name given.
    pub fn move_to_workspace_word(&mut self, args: &[&str]) -> Result<(), String> {
        let at = match self.target(args)? {
            Target::Number(number) => {
                self.move_to_workspace_number(number);
                return Ok(());
            }
            Target::Named(at) => at,
        };
        if !self.current().is_empty() {
            let (area, group) = (self.current().viewport(), self.current_mut().take_focus());
            self.displays[0].workspaces[at].put_group(group, area);
            self.focus = 0;
            self.displays[0].show(at);
        }
        self.tidy();
        Ok(())
    }

    /// The name of the workspace shown on the focused display, if it has
    /// one.
    #[must_use]
    pub fn workspace_name(&self) -> Option<&str> {
        let shown = self.displays[self.focus].active;
        (self.focus == 0)
            .then(|| self.names.get(shown))
            .flatten()
            .map(String::as_str)
    }

    /// A workspace number, or the place of the one named.
    fn target(&self, args: &[&str]) -> Result<Target, String> {
        ordinal(args).map(Target::Number).or_else(|error| {
            let named = match args {
                [name] => self.names.iter().position(|n| n == name),
                _ => None,
            };
            named.map(Target::Named).ok_or(error + ", or a workspace's name")
        })
    }
}

fn insert_named_slots(display: &mut super::Display, had: usize, want: usize) {
    for _ in had..want {
        let empty = display.workspaces[0].empty_like();
        display.workspaces.insert(had, empty);
        display.active += usize::from(display.active >= had);
        display.previous = display.previous.map(|p| p + usize::from(p >= had));
    }
}

/// Where a workspace command goes.
enum Target {
    /// Counted from 1 on the focused display.
    Number(usize),
    /// A named workspace's place on the first display.
    Named(usize),
}
