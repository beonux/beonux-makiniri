// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! One display: its workspaces, top to bottom, and the one it shows.

use crate::Strip;

#[derive(Clone, Debug)]
pub(super) struct Display {
    pub(super) workspaces: Vec<Strip>,
    /// The workspace shown.
    pub(super) active: usize,
    /// The workspace shown before it, for niri's focus-workspace-previous;
    /// none once that workspace is gone.
    pub(super) previous: Option<usize>,
    /// The platform's name for the display, kept across display changes.
    pub(super) key: u64,
    /// How many workspaces at the top are named (niri's named
    /// workspaces): kept even while empty.
    pub(super) named: usize,
}

impl Display {
    pub(super) fn new(strip: Strip, key: u64) -> Self {
        Self {
            workspaces: vec![strip],
            active: 0,
            previous: None,
            key,
            named: 0,
        }
    }

    pub(super) fn shown(&self) -> &Strip {
        &self.workspaces[self.active]
    }

    pub(super) fn shown_mut(&mut self) -> &mut Strip {
        &mut self.workspaces[self.active]
    }

    /// Show workspace `to`, remembering the one shown before.
    pub(super) fn show(&mut self, to: usize) {
        if to != self.active {
            self.previous = Some(self.active);
            self.active = to;
        }
    }

    /// Move what has the focus, with its dialogs, to workspace `to`, and
    /// show that one.
    pub(super) fn take_along(&mut self, to: usize) {
        if !self.shown().is_empty() {
            let (area, group) = (self.shown().viewport(), self.shown_mut().take_focus());
            self.workspaces[to].put_group(group, area);
            self.show(to);
        }
        self.tidy();
    }

    /// An empty workspace last, and no other empty one but the shown one
    /// and the named ones.
    pub(super) fn tidy(&mut self) {
        let mut at = 0;
        let last = self.workspaces.len() - 1;
        let named = self.named;
        self.workspaces.retain(|strip| {
            let keep = !strip.is_empty() || at == self.active || at == last || at < named;
            if !keep {
                shift_dropped(&mut self.active, &mut self.previous, at);
            }
            at += 1;
            keep
        });
        self.pad_empty();
    }

    fn pad_empty(&mut self) {
        while self.workspaces.len() <= self.named || self.workspaces.last().is_some_and(|s| !s.is_empty()) {
            let empty = self.workspaces[0].empty_like();
            self.workspaces.push(empty);
        }
    }
}

fn shift_dropped(active: &mut usize, previous: &mut Option<usize>, at: usize) {
    *active -= usize::from(at < *active);
    *previous = previous.and_then(|p| match at.cmp(&p) {
        std::cmp::Ordering::Less => Some(p - 1),
        std::cmp::Ordering::Equal => None,
        std::cmp::Ordering::Greater => Some(p),
    });
}
